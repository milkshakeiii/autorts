//! Match effects. All geometry is in world pixels until the last write. Clouds
//! affect a group once, so their footprints fade while marks follow the victims.

use super::colours::Colours;
use super::{Look, MatchArt, spot};
use crate::colors::Rgb;
use crate::palette::{self, Index};
use crate::present::Framebuffer;
use crate::sprites::Frame;
use crate::view::{Camera, VIEW_H, VIEW_W};
use autorts_sim::combat::{AbilityRules, CastTarget, EffectRules, Target};
use autorts_sim::combat_events::CombatEvent;
use autorts_sim::data::{AreaShape, AttackType, BuffOn, Resource};
use autorts_sim::game::{Game, Task};
use autorts_sim::map::TILE_PX;
use autorts_sim::terrain::{Pos, SUB};
use autorts_sim::world::Unit;
use std::f32::consts::TAU;

type Point = (i32, i32);
type Ink = [Index; 4];

// Shared stencils. 1 is the keyline, 2 the colour, 3 the lit edge, 4 the core.
// A different silhouette for each status keeps them legible without colour.
type Stamp = &'static [&'static str];
const STAR: Stamp = &["...3...", "..131..", ".12321.", "3344433", ".12321.", "..131..", "...3..."];
const PLUS: Stamp = &["..111..", "..131..", "1123211", "1334331", "1123211", "..121..", "..111.."];
const DROP: Stamp = &["...1...", "..131..", "..121..", ".13221.", "1322221", "1222221", ".11111."];
const DOWN: Stamp = &["11...11", "131.131", "1231321", ".12321.", "1.121.1", "1211121", ".12221.", "..111.."];
const CRACK: Stamp = &["111.111", "133.231", "132.221", "12.1221", "121.121", ".12.21.", "..111.."];
const BOLT: Stamp = &["..1111.", ".1321..", ".121...", "1333331", "...121.", "..121..", "..11..."];
const SHIELD: Stamp = &["..111..", "1133311", "1322221", "1321221", "1322221", ".13221.", "..121..", "...1..."];
const LOCK: Stamp = &[".11111.", ".13.31.", ".12.21.", "1333331", "1221221", "1221221", "1111111"];
const UP: Stamp = &["..111..", ".13331.", "1322231", "12.1.21", "..131..", "..121..", "..111.."];
// What a buff raises, all in the buffs' gold: a blade (damage), a bolt (attack speed),
// double chevrons (speed), an arrow (range), a shield (defenses), a cross (health).
const BLADE: Stamp = &["....111", "...1331", "..13321", "1.1321.", "13121..", ".131...", "13.11..", "11....."];
const AHEAD: Stamp = &["11..11..", "131.131.", ".131.131", "..131.13", ".121.121", "121.121.", "11..11.."];
const REACH: Stamp = &["...11..", "...131.", "1111331", "1333333", "1111321", "...121.", "...11.."];
// Cloud lobes share a dithered footprint. Stagger the lobes instead of
// redrawing a full opaque disc over the terrain.
const PUFF: Stamp = &[
    ".....333......",
    "....33333.....",
    "..33323223.33.",
    ".3322322223223",
    "33222222222222",
    "222.2.2.2.2.22",
    ".2.2.2.2.2.2..",
    "....2.2.2.2...",
];

#[derive(Clone, Copy, PartialEq)]
enum Hue {
    Poison,
    Frost,
    Acid,
    Stim,
    Shield,
    Lock,
    Life,
    Power,
    Pulse,
    Fire,
    Void,
}

/// Each hue's colour, and its lit edge's.
const HUES: [Rgb; 11] = [
    [126, 218, 40],
    [68, 203, 255],
    [221, 105, 232],
    [255, 83, 36],
    [56, 128, 255],
    [255, 185, 25],
    [46, 230, 153],
    [246, 223, 76],
    [124, 158, 255],
    [254, 145, 43],
    [187, 83, 236],
];

fn lit(c: Rgb) -> Rgb {
    c.map(|v| 255 - (255 - v) / 3)
}

/// The colours the effects are drawn in, for the match's colours to be fitted to.
pub(super) fn hues() -> impl Iterator<Item = Rgb> {
    HUES.into_iter().flat_map(|c| [c, lit(c)])
}

/// Every hue as a match draws it. They're matched as the units' skins are, never to a team's
/// entries, so a poison mark stays green on either side.
pub(super) struct Inks([Ink; HUES.len()]);

impl Inks {
    pub fn new(c: &Colours) -> Inks {
        Inks(HUES.map(|rgb| [palette::UNIT_OUTLINE, c.nearest(rgb), c.nearest(lit(rgb)), palette::WHITE]))
    }

    fn of(&self, hue: Hue) -> Ink {
        self.0[hue as usize]
    }

    /// The veil's colours on an invisible unit.
    pub fn veil(&self) -> Ink {
        self.of(Hue::Void)
    }
}

fn point(p: Pos) -> Point {
    (p.x / SUB, p.y / SUB)
}
fn pixels(r: i64) -> i32 {
    (r / SUB as i64).clamp(0, i32::MAX as i64) as i32
}
fn add((x, y): Point, dx: i32, dy: i32) -> Point {
    (x + dx, y + dy)
}

fn polar(p: Point, angle: f32, rx: i32, ry: i32) -> Point {
    let (sin, cos) = angle.sin_cos();
    add(p, (cos * rx as f32).round() as i32, (sin * ry as f32).round() as i32)
}

fn between(a: Point, b: Point, t: f32) -> Point {
    add(a, ((b.0 - a.0) as f32 * t).round() as i32, ((b.1 - a.1) as f32 * t).round() as i32)
}

pub(super) struct Layer<'a> {
    pub art: &'a MatchArt,
    pub game: &'a Game,
    pub cam: Camera,
    pub player: Option<u8>,
    pub fb: &'a mut Framebuffer,
}

impl Layer<'_> {
    fn ink(&self, hue: Hue) -> Ink {
        self.art.effects.of(hue)
    }

    fn sees(&self, (x, y): Point) -> bool {
        self.player.is_none_or(|p| self.game.visible(p, x.div_euclid(TILE_PX), y.div_euclid(TILE_PX)))
    }

    /// Where a unit's drawn, to a pixel.
    fn at(&self, u: &Unit) -> Point {
        let (x, y) = self.art.at(u);
        (x as i32, y as i32)
    }

    fn in_view(&self, (x, y): Point, pad: i32) -> bool {
        let (x, y) = (x - self.cam.x, y - self.cam.y);
        x >= -pad && y >= -pad && x < VIEW_W + pad && y < VIEW_H + pad
    }

    fn pixel(&mut self, p: Point, c: Index) {
        if self.in_view(p, 0) && self.sees(p) {
            self.fb.set(p.0 - self.cam.x, p.1 - self.cam.y, c);
        }
    }

    fn stamp(&mut self, at: Point, shape: Stamp, ink: Ink) {
        let corner = add(at, -(shape[0].len() as i32 / 2), -(shape.len() as i32 / 2));
        for (y, row) in shape.iter().enumerate() {
            for (x, shade) in row.bytes().enumerate() {
                if shade != b'.' {
                    self.pixel(add(corner, x as i32, y as i32), ink[(shade - b'1') as usize]);
                }
            }
        }
    }

    fn mote(&mut self, p: Point, ink: Ink) {
        self.pixel(add(p, 0, 1), ink[0]);
        self.pixel(add(p, 1, 0), ink[1]);
        self.pixel(p, ink[2]);
    }

    // A broken outline leaves terrain readable. Keep dashes the same length
    // on a one-tile impact and a ten-tile detection field.
    fn ring(&mut self, p: Point, radius: i32, ink: Ink, phase: i32, stride: i32) {
        if radius < 1 || !self.in_view(p, radius) {
            return;
        }
        let n = radius.saturating_mul(7).min(8192);
        for i in 0..n {
            let d = (i + phase).rem_euclid(stride);
            if d > 4 {
                continue;
            }
            let at = polar(p, TAU * i as f32 / n as f32, radius, radius);
            self.pixel(add(at, 0, 1), ink[0]);
            self.pixel(at, ink[if d < 2 { 2 } else { 1 }]);
        }
    }

    fn burst(&mut self, p: Point, age: i32, ink: Ink, size: i32) {
        if age >= 10 || !self.in_view(p, size + 4) {
            return;
        }
        if age < 4 {
            self.stamp(p, STAR, ink);
            for d in 3..(size * (4 - age) / 5) {
                for side in [-1, 1] {
                    self.pixel(add(p, side * d, 0), ink[2]);
                    self.pixel(add(p, 0, side * d), ink[2]);
                }
            }
        }
        for i in 0..7 {
            let a = TAU * i as f32 / 7.0 + 0.32;
            let r = size * (age + 2) * (18 - age) / 110;
            let q = polar(p, a, r, r * 3 / 4);
            if age < 7 {
                self.mote(q, ink);
                if age < 5 && size >= 15 && i % 2 == 0 {
                    self.stamp(q, STAR, ink);
                }
            } else {
                self.pixel(q, ink[1]);
            }
            if age < 5 {
                self.pixel(polar(p, a, r - 2, r * 3 / 4 - 2), ink[3]);
            }
        }
    }

    // These links are instantaneous. They never delay the hit or invent a projectile.
    fn link(&mut self, a: Point, b: Point, age: i32, ink: Ink) {
        if age >= 7 {
            return;
        }
        let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).min(4096);
        for i in 1..n {
            if (i + age) % 9 < age {
                continue;
            }
            let p = between(a, b, i as f32 / n as f32);
            if age < 3 {
                self.pixel(add(p, 0, 1), ink[1]);
            }
            self.pixel(p, ink[if age < 2 { 3 } else { 2 }]);
            if i % 32 == 16 && age < 4 {
                self.stamp(p, STAR, ink);
            }
        }
    }

    fn cloud(&mut self, p: Point, r: i32, age: i32, hue: Hue) {
        let ink = self.ink(hue);
        if age >= 20 || !self.in_view(p, r + 8) {
            return;
        }
        if age < 12 {
            self.ring(p, r, ink, age, 8 + age);
        }
        if hue == Hue::Pulse {
            for t in [age, age - 4] {
                if !(0..11).contains(&t) {
                    continue;
                }
                let wave = r * (t + 1) / 11;
                self.ring(p, wave, ink, t, 6);
                self.ring(p, wave - 2, self.ink(Hue::Frost), -t, 8);
                for i in 0..9 {
                    let a = i as f32 * TAU / 9.0 + t as f32 * 0.08;
                    self.stamp(polar(p, a, wave, wave), STAR, ink);
                }
            }
            return;
        }
        // Golden-angle scatter, stable while the camera moves. The outline has
        // the real radius at once. Small wisps curl upwards and disperse.
        let count = (r * 5 / 4).clamp(12, 125);
        for i in 0..count {
            let t = age - i % 4;
            if !(0..16).contains(&t) {
                continue;
            }
            let a = i as f32 * 2.399963 + t as f32 * 0.015;
            let d = (((i as f32 + 0.5) / count as f32).sqrt() * (r - 3).max(0) as f32) as i32;
            let q = polar(p, a, d, d);
            let q = add(q, 0, -t / 2);
            if t < 11 && i % 4 != 1 {
                self.stamp(q, PUFF, ink);
                if i % 3 == 0 {
                    self.stamp(add(q, 5, -3), PUFF, ink);
                }
            } else if hue == Hue::Frost && i % 4 == 1 && t < 13 {
                self.stamp(q, STAR, ink);
            } else {
                self.mote(q, ink);
            }
        }
    }

    // Flecks from one place to another, one behind the next.
    fn stream(&mut self, a: Point, b: Point, age: i32, ink: Ink) {
        for i in 0..6 {
            let t = age * 2 - i * 2;
            if !(0..=12).contains(&t) {
                continue;
            }
            let p = between(a, b, t as f32 / 12.0);
            // (Each on its own side of the line, out and back in.)
            let bow = ((t * (12 - t)) as f32 / 36.0 * (i % 3 - 1) as f32 * 5.0) as i32;
            let across = if (b.0 - a.0).abs() > (b.1 - a.1).abs() { (0, bow) } else { (bow, 0) };
            let p = add(p, across.0, across.1);
            self.mote(p, ink);
            if i % 2 == 0 {
                self.stamp(p, STAR, ink);
            }
        }
    }

    // What an attack that was paid for trails behind it in the air.
    pub(super) fn trail(&mut self, was: (f32, f32), now: (f32, f32), paid: [bool; 2]) {
        let (dx, dy) = (now.0 - was.0, now.1 - was.1);
        let d = dx.hypot(dy);
        if d < 0.5 {
            return;
        }
        for (on, hue) in [(paid[0], Hue::Pulse), (paid[1], Hue::Stim)] {
            let ink = self.ink(hue);
            for i in (0..if on { 18 } else { 0 }).rev() {
                let at = |side: f32| {
                    let (x, y) = (now.0 - dx / d * i as f32 - dy / d * side, now.1 - dy / d * i as f32 + dx / d * side);
                    (x.round() as i32, y.round() as i32)
                };
                if i < 11 {
                    self.pixel(at(-1.0), ink[1]);
                    self.pixel(at(1.0), ink[1]);
                }
                self.pixel(at(0.0), ink[if i < 6 { 3 } else if i < 13 { 2 } else { 1 }]);
            }
        }
    }

    // A unit's mana bar, for the second after some of it is burnt: right under its health
    // bar, as it was, then what went flaring white and burning away down to what's left.
    // Meanwhile it drips off the unit, and burns up on the way down.
    fn drained(&mut self, id: u32, was: i64, now: i64, age: i32) {
        let g = self.game;
        let (Some(u), Some(l)) = (g.world.unit(id), self.art.looks.get(&id)) else { return };
        let Some(q) = self.visible_body(Target::Unit(id), None) else { return };
        let w = 2 * self.art.kinds[u.kind].ring.0;
        let max = g.max_mana(u.owner, u.kind).max(1);
        let along = |mana: i64| ((w - 2) as i64 * mana.clamp(0, max) / max) as i32;
        let (left, all) = (along(now), along(was));
        let end = left + (all - left) * (18 - age).clamp(0, 12) / 12;
        let (blue, fire) = (self.ink(Hue::Pulse), self.ink(Hue::Fire));
        let (x, y) = self.at(u);
        let corner = (x - w / 2, y - self.rest(u, l).ay.round() as i32 - 3);
        for i in 0..w {
            let c = match i - 1 {
                k if (0..left).contains(&k) => blue[1],
                k if (left..end).contains(&k) => match age {
                    0..3 => blue[1],
                    3..6 => fire[3],
                    _ => fire[1],
                },
                _ => palette::BAR_BACK,
            };
            for (j, c) in [palette::BAR_BACK, c, c, palette::BAR_BACK].into_iter().enumerate() {
                self.pixel(add(corner, i, j as i32), c);
            }
        }
        for (i, across) in [-5, 4, -1, 7, -7, 2, 5].into_iter().enumerate() {
            let t = age - 2 - i as i32 * 2;
            if (0..9).contains(&t) {
                self.stamp(add(q, across * w / 24, t * 2 - 6), DROP, if t < 6 { blue } else { fire });
            }
        }
    }

    // Everyone in a place raised at once: a ring that opens to its real size, sparks rising
    // inside it.
    fn rally(&mut self, p: Point, r: i32, age: i32, ink: Ink) {
        if age >= 20 || !self.in_view(p, r + 8) {
            return;
        }
        self.ring(p, r * (age + 2).min(8) / 8, ink, age, 7 + age);
        let count = (r / 3).clamp(8, 40);
        for i in 0..count {
            let t = age - i % 5;
            if !(0..13).contains(&t) {
                continue;
            }
            let d = (((i as f32 + 0.5) / count as f32).sqrt() * r as f32) as i32;
            let q = add(polar(p, i as f32 * 2.399963, d, d), 0, -t);
            for j in 0..(5 - t / 3) {
                self.pixel(add(q, 0, j), ink[if j == 0 { 3 } else { 1 }]);
            }
        }
    }

    // A unit's picture at rest, which its bars and marks sit above.
    fn rest(&self, u: &Unit, l: &Look) -> &'static Frame {
        let k = &self.art.kinds[u.kind];
        let s = &self.art.set.units[k.sprite];
        if k.air { s.fly[l.facing].first().unwrap_or(&s.stand[l.facing]) } else { &s.stand[l.facing] }
    }

    fn visible_body(&self, target: Target, landed: Option<Pos>) -> Option<Point> {
        let Some(pos) = spot(self.game, target) else {
            // A killing hit still has a location.
            return landed.map(point).filter(|&p| self.sees(p));
        };
        if self.player.is_some_and(|p| !self.game.can_see(p, target)) {
            return None;
        }
        match target {
            Target::Unit(id) => {
                let unit = self.game.world.unit(id)?;
                if unit.hidden {
                    return None;
                }
                let anchor = self.art.body_pixel(self.art.looks.get(&id)?);
                if let Some(at) = landed {
                    let (x, y) = point(at);
                    let (px, py) = point(pos);
                    self.sees((x, y)).then_some((x + anchor.0 - px, y + anchor.1 - py))
                } else {
                    Some(anchor)
                }
            }
            Target::Building(_) => self.art.target_pixel(self.game, target),
        }
    }

    fn area(&mut self, source: Point, at: Point, area: (AreaShape, i64, i64), reach: i32, age: i32) {
        let (shape, r, full) = (area.0, pixels(area.1), pixels(area.2));
        if age >= 12 || !self.sees(at) {
            return;
        }
        let ink = self.ink(Hue::Fire);
        let angle = ((at.1 - source.1) as f32).atan2((at.0 - source.0) as f32);
        match shape {
            AreaShape::Splash => {
                if age < 7 && full < r {
                    self.ring(at, full, ink, age, 9);
                }
                self.ring(at, r, ink, age, 8 + age * 2);
                if age < 7 {
                    self.ring(at, r * (age + 1) / 7, ink, age, 7);
                }
            }
            AreaShape::Line => {
                if !self.sees(source) || source == at {
                    return;
                }
                let end = polar(source, angle, reach, reach);
                for sign in [-1, 1] {
                    let edge = |p| polar(p, angle + TAU / 4.0, r * sign, r * sign);
                    self.link(edge(source), edge(end), age, ink);
                }
                for i in 1..=(reach / 12).clamp(0, 100) {
                    let p = polar(source, angle, i * 12, i * 12);
                    let h = (10 - age - i % 3).max(0);
                    for dy in 0..h {
                        let w = (h - dy) / 3;
                        for dx in -w..=w {
                            self.pixel(add(p, dx, -dy), ink[if dx == -w { 2 } else { 1 }]);
                        }
                    }
                }
            }
            AreaShape::Cone => {
                // The sim clips a disc centred on the impact to the forward half-plane.
                if !self.sees(source) {
                    return;
                }
                let (dx, dy) = ((at.0 - source.0) as i64, (at.1 - source.1) as i64);
                for i in 0..48 {
                    let a = angle + TAU * i as f32 / 48.0;
                    let q = polar(at, a, r, r);
                    if (q.0 - source.0) as i64 * dx + (q.1 - source.1) as i64 * dy > 0 {
                        self.mote(q, ink);
                        if i % 5 == 0 {
                            self.link(at, q, age, ink);
                        }
                    }
                }
            }
            AreaShape::Bounce => {} // Uses the real victim sequence above the units.
        }
    }

    fn events(&mut self, ground: bool) {
        let g = self.game;
        for (tick, event) in g.combat_events.recent() {
            let age = self.art.clock().saturating_sub(*tick) as i32;
            match event {
                CombatEvent::Cast { caster, kind, ability, target, at } => {
                    let rules = &g.combat_kinds[*kind].abilities[*ability].rules;
                    let (hue, radius) = match rules {
                        AbilityRules::PoisonCloud { radius, .. } => (Hue::Poison, Some(*radius)),
                        AbilityRules::SlowCloud { radius, .. } => (Hue::Frost, Some(*radius)),
                        AbilityRules::Emp { radius, .. } => (Hue::Pulse, Some(*radius)),
                        // Its veil comes down over it instead (`MatchArt::blit_veiled`).
                        AbilityRules::Invisibility { .. } => continue,
                        AbilityRules::Stim { .. } => (Hue::Stim, None),
                        AbilityRules::Lockdown { .. } => (Hue::Lock, None),
                        AbilityRules::Matrix { .. } => (Hue::Shield, None),
                        AbilityRules::SpellAttack { .. } => (Hue::Fire, None),
                        AbilityRules::Deathtouch { .. } => (Hue::Void, None),
                        AbilityRules::Heal { .. } => (Hue::Life, None),
                        // Fire goes in, and only its own mana comes off it blue: with a blue link
                        // it looked like a gain (Henry, 2026-12-21).
                        AbilityRules::ManaBurn { .. } => (Hue::Fire, None),
                        AbilityRules::Blink { .. } => (Hue::Void, None),
                        AbilityRules::Buff { on: BuffOn::Area, radius, .. } => (Hue::Power, Some(*radius)),
                        AbilityRules::Buff { .. } => (Hue::Power, None),
                        _ => continue,
                    };
                    let p = point(*at);
                    // It's gone from where it was, and there where it's going: a flash and a
                    // closing ring at one, a flash at the other, and a trail between. (No ring
                    // where it lands: Henry, 2026-12-21.)
                    if let (AbilityRules::Blink { .. }, CastTarget::Point(to)) = (rules, target) {
                        let (a, b) = (p, point(*to));
                        let size = pixels(g.world.kinds[*kind].radius as i64).max(8) + 6;
                        let ink = self.ink(hue);
                        if ground {
                            if age < 10 {
                                self.ring(a, size * (10 - age) / 10, ink, age, 6);
                            }
                        } else if age < 12 {
                            let up = self.game.world.unit(*caster).zip(self.art.looks.get(caster)).map_or(0, |(u, l)| self.art.body_pixel(l).1 - self.at(u).1);
                            let (a, b) = (add(a, 0, up), add(b, 0, up));
                            self.burst(a, age, ink, 12);
                            self.link(a, b, age, ink);
                            self.burst(b, age, ink, 19);
                        }
                        continue;
                    }
                    if ground {
                        if let Some(r) = radius
                            && self.sees(p)
                        {
                            if hue == Hue::Power {
                                self.rally(p, pixels(r), age, self.ink(hue));
                            } else {
                                self.cloud(p, pixels(r), age, hue);
                            }
                        }
                        continue;
                    }
                    if age >= 12 {
                        continue;
                    }
                    let ink = self.ink(hue);
                    let from = self.visible_body(Target::Unit(*caster), None);
                    if let Some(q) = from {
                        self.burst(q, age, ink, 12);
                    }
                    let dest = match *target {
                        _ if radius.is_some() => self.sees(p).then_some(p),
                        CastTarget::Myself => continue,
                        CastTarget::Point(_) => self.sees(p).then_some(p),
                        CastTarget::Unit(id) => {
                            let hit = matches!(hue, Hue::Fire | Hue::Void).then_some(*at);
                            self.visible_body(Target::Unit(id), hit)
                        }
                        CastTarget::Building(id) => self.visible_body(Target::Building(id), Some(*at)),
                    };
                    if let Some(q) = dest {
                        if let Some(src) = from
                            && radius.is_none()
                        {
                            self.link(src, q, age, ink);
                        }
                        if hue == Hue::Life {
                            self.stamp(add(q, 0, -age - 3), PLUS, ink);
                        } else {
                            self.burst(q, age, ink, 19);
                        }
                    }
                }
                CombatEvent::Drained { unit, was, now } => {
                    if !ground {
                        self.drained(*unit, *was, *now, age);
                    }
                }
                CombatEvent::Strike { source, from, at, area, reach, kind, effects, paid, hits, travelled } => {
                    if age >= 12 {
                        continue;
                    }
                    let origin = point(*from);
                    let aim = point(*at);
                    if ground {
                        if let Some(area) = *area {
                            if matches!(area.0, AreaShape::Line | AreaShape::Cone)
                                && self.visible_body(*source, None).is_none()
                            {
                                continue;
                            }
                            self.area(origin, aim, area, pixels(*reach), age);
                        }
                        continue;
                    }
                    let special = *kind == AttackType::Special || area.is_some();
                    let bounce = matches!(area, Some((AreaShape::Bounce, ..)));
                    let ink = self.ink(if bounce { Hue::Void } else { Hue::Fire });
                    let src = self.visible_body(*source, None);
                    if special
                        && !travelled
                        && let Some(q) = src
                    {
                        self.burst(q, age, ink, 13);
                    }
                    // One paid for with health: it drips off who struck.
                    if paid[1]
                        && let Some(q) = src
                        && age < 10
                    {
                        for i in -1..=1 {
                            self.stamp(add(q, i * 9, age + i.abs() * 3), DROP, self.ink(Hue::Stim));
                        }
                    }
                    let mut previous = None;
                    for (i, &(t, pos)) in hits.iter().enumerate() {
                        let Some(q) = self.visible_body(t, Some(pos)) else {
                            previous = None;
                            continue;
                        };
                        if special {
                            if i == 0
                                && !travelled
                                && (bounce || area.is_none())
                                && let Some(p) = src
                            {
                                self.link(p, q, age, ink);
                            } else if bounce && let Some(p) = previous {
                                self.link(p, q, age, ink);
                            }
                            self.burst(q, age, ink, if i == 0 { 16 } else { 9 });
                        }
                        previous = Some(q);
                        // One that was paid for sparkles in the colour of what paid: mana's
                        // blue, blood's red.
                        for (on, hue) in [(paid[0], Hue::Pulse), (paid[1], Hue::Stim)] {
                            if on {
                                // (A shot strikes lower than the middle of a body.)
                                let q = if *travelled { add(q, 0, (point(pos).1 - q.1) / 2) } else { q };
                                self.burst(q, age, self.ink(hue), if i == 0 { 18 } else { 9 });
                            }
                        }
                        // What it takes comes back to who dealt it.
                        if effects.iter().any(|e| matches!(e, EffectRules::Lifelink { .. }))
                            && let Some(p) = self.visible_body(*source, None)
                        {
                            let ink = self.ink(Hue::Life);
                            self.stream(q, p, age, ink);
                            if i == 0 && age >= 6 {
                                self.stamp(add(p, 0, 2 - age), PLUS, ink);
                            }
                        }
                        if matches!(t, Target::Unit(_)) {
                            for (j, e) in effects.iter().enumerate() {
                                let hue = match e {
                                    EffectRules::Poison { .. } => Hue::Poison,
                                    EffectRules::Slow { .. } => Hue::Frost,
                                    EffectRules::Weaken { .. } => Hue::Acid,
                                    EffectRules::Lifelink { .. } => continue,
                                };
                                self.burst(q, age, self.ink(hue), 8 + (j % 4) as i32 * 3);
                            }
                        }
                    }
                }
            }
        }
    }

    fn aura(&mut self, at: Point, radius: i64, (ring, motes): (Hue, Hue)) {
        let r = pixels(radius);
        let phase = (self.art.clock() % 32) as i32;
        self.ring(at, r, self.ink(ring), phase, 16);
        for i in 0..8 {
            self.mote(polar(at, i as f32 * TAU / 8.0, r, r), self.ink(motes));
        }
    }

    pub(super) fn ground(&mut self, shown: &[(&Unit, &Look)], selected: &[u32], buildings: &[u32]) {
        self.events(true);
        let g = self.game;
        for &(u, _) in shown {
            if !selected.contains(&u.id) || g.fighter(u.id).is_none_or(|f| f.morph.is_some()) {
                continue;
            }
            if g.combat_kinds[u.kind].detects() {
                self.aura(self.at(u), g.sight(u.owner, u.kind), (Hue::Pulse, Hue::Frost));
            }
            for a in &g.combat_kinds[u.kind].abilities {
                if let AbilityRules::Buff { on: BuffOn::Aura, radius, .. } = a.rules {
                    self.aura(self.at(u), radius, (Hue::Power, Hue::Power));
                }
            }
        }
        for &id in buildings {
            let Some(b) = g.building(id) else { continue };
            let kind = &g.building_combat[b.kind];
            if b.complete && kind.detects && self.player.is_none_or(|p| p == b.owner) {
                self.aura(point(g.building_center(b)), kind.sight, (Hue::Pulse, Hue::Frost));
            }
        }
    }

    // A slower, smaller cross for natural recovery than the one on a heal.
    fn regeneration(&mut self, at: Point, id: u32, mana: bool) {
        let phase = ((self.art.clock() + id as u64 * 7) % 32) as i32;
        if phase >= 13 {
            return;
        }
        let p = add(at, 0, -phase / 2);
        let ink = self.ink(if mana { Hue::Pulse } else { Hue::Life });
        if mana {
            self.mote(p, ink);
        } else {
            for (x, y) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
                self.pixel(add(p, x, y), ink[1]);
            }
            self.pixel(p, ink[3]);
            if phase < 8 {
                self.stamp(p, PLUS, ink);
            }
        }
    }

    fn marks(&mut self, u: &Unit, l: &Look, selected: bool) {
        let g = self.game;
        let Some(f) = g.fighter(u.id) else { return };
        let kind = &g.combat_kinds[u.kind];
        let k = &self.art.kinds[u.kind];
        let rest = self.rest(u, l);
        let (x, y) = self.at(u);
        let top = y - rest.ay.round() as i32;
        let mid = self.art.body_pixel(l);
        let phase = ((self.art.clock() + u.id as u64 * 5) % 24) as i32;
        let radius = (k.ring.0 / 2).max(7);
        let matrix = f.matrix.is_some_and(|(hp, ticks)| hp > 0 && ticks > 0);
        if matrix {
            // A moving broken rim, open at the top and bottom to leave the picture visible.
            let ink = self.ink(Hue::Shield);
            let (rx, ry) = ((rest.w as i32 / 2 + 3).max(10), (rest.h as i32 / 2 + 3).max(9));
            for side in [-1, 1] {
                for i in -ry..=ry {
                    let a = i as f32 / ry as f32;
                    let p = polar(mid, a, rx * side, ry);
                    self.pixel(p, ink[1]);
                    if (i - phase).rem_euclid(12) < 4 {
                        self.pixel(add(p, side, 0), ink[2]);
                    }
                }
            }
        }
        if f.locked > 0 {
            let ink = self.ink(Hue::Lock);
            for side in [-1, 1] {
                let x = side * (rest.w as i32 / 2 + 2);
                for i in -5..=5 {
                    self.pixel(add(mid, x, i), ink[0]);
                    self.pixel(add(mid, x + side, i), ink[2]);
                    if i.abs() == 5 {
                        for j in 1..4 {
                            self.pixel(add(mid, x - side * j, i), ink[1]);
                        }
                    }
                }
            }
        }
        if !f.poisons.is_empty() && phase < 15 {
            self.mote(add(mid, -radius, 6 - phase), self.ink(Hue::Poison));
        }
        if f.stim.is_some() && phase < 12 {
            self.mote(add(mid, radius, 5 - phase), self.ink(Hue::Stim));
        }
        if kind.regen > 0 && f.hp > 0 && f.hp < kind.health {
            self.regeneration(add(mid, rest.w as i32 / 2 + 3, 1), u.id, false);
        }
        if selected && kind.mana.is_some_and(|(_, _, gain)| gain > 0 && f.mana < g.max_mana(u.owner, u.kind)) {
            self.regeneration(add(mid, -radius - 1, 0), u.id, true);
        }
        if let Some(work) = l.work
            && work % 18 < 5
        {
            let ink = match g.tasks.get(&u.id) {
                Some(Task::Gather { resource, .. }) => {
                    let (edge, colour) = match resource {
                        Resource::Matter => (palette::MATTER_EDGE, palette::MATTER),
                        Resource::Energy => (palette::ENERGY_EDGE, palette::ENERGY),
                    };
                    [palette::UNIT_OUTLINE, edge, colour, palette::WHITE]
                }
                _ => self.ink(Hue::Power),
            };
            let at = polar(mid, TAU * (2.0 - l.facing as f32) / 8.0, radius + 3, radius);
            self.stamp(at, STAR, ink);
        }
        // A beneficial research modifier has no timer. Keep it quiet until selection.
        let buff = selected
            && kind
                .research
                .iter()
                .any(|(id, _, add)| *add > 0.0 && g.player(u.owner).research.get(id).is_some_and(|&n| n > 0));
        let marks = [
            (!f.poisons.is_empty(), DROP, Hue::Poison),
            (f.slow.is_some(), DOWN, Hue::Frost),
            (f.weaken.0 > 0, CRACK, Hue::Acid),
            (f.stim.is_some(), BOLT, Hue::Stim),
            (matrix, SHIELD, Hue::Shield),
            (f.locked > 0, LOCK, Hue::Lock),
            (buff, UP, Hue::Power),
            (f.raised.damage_percent > 0, BLADE, Hue::Power),
            (f.raised.attack_percent > 0, BOLT, Hue::Power),
            (f.raised.move_percent > 0, AHEAD, Hue::Power),
            (f.raised.range > 0, REACH, Hue::Power),
            (f.raised.defenses != [0; 3], SHIELD, Hue::Power),
            (f.raised.regen > 0, PLUS, Hue::Power),
        ];
        let n = marks.iter().filter(|m| m.0).count() as i32;
        let mut mark = (x - 4 * (n - 1), top - 11);
        for (_, shape, hue) in marks.into_iter().filter(|m| m.0) {
            let ink = self.ink(hue);
            self.stamp(mark, shape, ink);
            if hue == Hue::Acid && f.weaken.0 > 1 {
                for i in 0..f.weaken.0.min(4) as i32 {
                    self.pixel(add(mark, -3 + i * 2, -4), ink[2]);
                }
            }
            mark.0 += 8;
        }
    }

    pub(super) fn foreground(&mut self, shown: &[(&Unit, &Look)], selected: &[u32]) {
        self.events(false);
        for &(u, l) in shown {
            if self.in_view(self.at(u), 160) {
                self.marks(u, l, selected.contains(&u.id));
            }
        }
        for b in &self.game.buildings {
            let k = &self.game.building_kinds[b.kind];
            if b.complete
                && b.hp > 0
                && b.hp < k.hp
                && self.game.building_combat[b.kind].regen > 0
                && self.player.is_none_or(|p| self.game.can_see(p, Target::Building(b.id)))
            {
                self.regeneration(point(self.game.building_center(b)), b.id, false);
            }
        }
    }
}

#[cfg(test)]
mod tests;

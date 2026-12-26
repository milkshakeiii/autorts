//! A travelling breath of fire. The leading edge is the simulation's single shot.
//! Both the match and the sprite demo use the same flame and the sheet's colour strip.

use crate::palette::Index;
use crate::present::{FB_W, Framebuffer};
use crate::sprites::{SpriteSet, UnitSprites};
use crate::view::{Camera, VIEW_H, VIEW_W};
use std::f64::consts::PI;
use std::ops::RangeInclusive;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Flame {
    mouth: (f32, f32),
    travel: u32,
    open: u32,
    colors: [Index; 8],
}

impl Flame {
    pub fn launch(
        set: &SpriteSet,
        unit: &UnitSprites,
        mouth: (f32, f32),
        travel: u32,
        frames_per_tick: f32,
        paint: impl Fn(Index) -> Index,
    ) -> Option<Self> {
        if unit.stream_frames == 0 {
            return None;
        }
        let colors = std::array::from_fn(|i| paint(set.pixel(&unit.shot[0], i, 0)));
        let open = (unit.stream_frames as f32 / frames_per_tick).ceil() as u32;
        Some(Self { mouth, travel: travel.max(1), open: open.max(1), colors })
    }

    /// Keep drawing the last part of the stream as the impact starts.
    pub fn tail(&self, fb: &mut Framebuffer, cam: Camera, target: (f32, f32), age: u32, shows: RangeInclusive<f32>) {
        self.draw(fb, cam, target, self.travel + age, shows);
    }

    /// Draws what's in `shows` of the stream, from 0 at the mouth to 1 at the target
    /// (`fog::shows`).
    pub fn draw(&self, fb: &mut Framebuffer, cam: Camera, target: (f32, f32), age: u32, shows: RangeInclusive<f32>) {
        if age >= self.travel + self.open - 1 {
            return;
        }
        let (x, y) = (f64::from(self.mouth.0), f64::from(self.mouth.1));
        let (dx, dy) = (f64::from(target.0) - x, f64::from(target.1) - y);
        let length = dx.hypot(dy);
        if length < 1.0 {
            return;
        }
        let (nx, ny) = (dx / length, dy / length);
        let (x, y) = (x - cam.x as f64, y - cam.y as f64);
        // Start with a short tongue emerging from the lips. Once the jaw closes,
        // the rear advances at the same speed. Clip the front at the target.
        let initial = length.min(if dx == 0.0 && dy < 0.0 { 11.0 } else { 10.0 });
        let speed = (length - initial) / self.travel as f64;
        let t = age as f64;
        let seen = |u: f64| shows.contains(&((u / length).clamp(0.0, 1.0) as f32));
        let front = initial + t * speed;
        let back = (age + 1).saturating_sub(self.open) as f64 * speed;
        let end = length.min(front);
        let bounds = |origin: f64, direction: f64, limit: i32| {
            let a = origin + direction * back;
            let b = origin + direction * end;
            ((a.min(b).floor() as i32 - 12).max(0))..=((a.max(b).ceil() as i32 + 12).min(limit - 1))
        };
        let xs = bounds(x, nx, VIEW_W);
        let ys = bounds(y, ny, VIEW_H);
        if xs.is_empty() || ys.is_empty() {
            return;
        }
        // Work in coordinates along and across the shot, even on diagonals.
        let open = age < self.open;
        let width = (front - back).max(1.0);
        let axis = |u: f64| {
            let drag = front - u;
            let bow = (PI * ((u - back) / width).clamp(0.0, 1.0)).sin();
            (u / 10.0).min(1.0)
                * (0.85 * (0.30 * drag - 0.67 * t).sin() + 0.43 * (0.54 * drag + 0.32 * t).sin()
                    - nx * (0.6 + 1.15 * bow))
        };
        for sy in ys {
            for sx in xs.clone() {
                let (rx, ry) = (sx as f64 - x, sy as f64 - y);
                let u = rx * nx + ry * ny;
                let v = ry * nx - rx * ny;
                if u < back || u > end + 6.5 || u > length + 2.0 || v.abs() > 12.0 {
                    continue;
                }
                let heat = heat(u - back, front - u, v - axis(u), t, open);
                if let Some(level) = heat.filter(|_| seen(u)) {
                    fb.px[sy as usize * FB_W + sx as usize] = self.colors[level];
                }
            }
        }

        // A few detached embers along the flanks.
        for i in 0..9 {
            let a = i as f64;
            let u = front - (6.0 + a * 5.2 + (t * 1.4 + a * 2.0) % 6.0);
            if u < back + 6.0 || u < 10.0 || u >= length - 2.0 || !seen(u) {
                continue;
            }
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let h = side * (5.5 + 1.35 * (a * 3.0 + t * 0.6).cos() + 0.6 * (t * 0.95 + a).sin());
            let (sx, sy) = ((x + u * nx - h * ny).round() as i32, (y + u * ny + h * nx).round() as i32);
            let mut spark = |x, y, level| {
                if (0..VIEW_W).contains(&x) && (0..VIEW_H).contains(&y) {
                    fb.px[y as usize * FB_W + x as usize] = self.colors[level];
                }
            };
            if i % 3 == 1 {
                spark(sx - nx.round() as i32, sy - ny.round() as i32, 1);
            }
            spark(sx, sy, if i % 3 == 0 { 4 } else { 2 });
        }
    }
}

/// Sample the flame from the outside in. The core widens away from the mouth, then
/// tapers as the tail breaks up. All distances are in native sprite pixels.
fn heat(along: f64, drag: f64, v: f64, t: f64, open: bool) -> Option<usize> {
    let r = v.abs();
    let flow = (along / if open { 10.0 } else { 15.0 }).min(1.0);
    let taper = (along / (along + drag).clamp(1.0, 48.0)).min(1.0);
    let tail = if open { 1.0 } else { 0.27 + 0.73 * (along / 20.0).min(1.0) };
    let blade = 0.5 + 0.5 * (0.48 * drag + 0.93 * t + if v > 0.0 { 1.0 } else { 0.0 }).sin();
    let flicker = 1.3 * (0.35 * drag - 0.53 * t + if v > 0.0 { 2.0 } else { 0.0 }).sin()
        + 0.7 * (0.73 * drag + 0.64 * t).cos();
    let base = if open { 1.16 } else { 0.85 };
    let mut radius = tail * (base + flow * (1.12 + 1.9 * taper + 0.83 * blade + 0.6 * flicker));
    radius += flow * (1.2 - (drag - 6.0).abs() / 7.0).max(0.0);
    if open {
        radius = radius.max(1.54 + 0.94 * flow);
    }
    if drag < 7.0 {
        let cap = (34.2 - (drag - 0.75).powi(2)).max(0.0).sqrt();
        radius = if drag < 0.75 { cap } else { radius.max(cap) };
    }
    let mut depth = radius - r;
    // Smaller tongues peel off alternately on the two sides.
    for (i, at) in [10.0, 16.0, 23.0, 33.0, 42.0].into_iter().enumerate() {
        if along < 7.0 || (drag - at).abs() > 8.25 {
            continue;
        }
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let phase = drag - at + 1.25 * (t * 0.85 + i as f64).sin();
        if (-5.0..=7.0).contains(&phase) {
            let center = 3.3 + 0.16 * phase + (0.41 * phase + t * 0.65 + i as f64).sin() + 0.075 * (32.0 - drag);
            depth = depth.max(((7.0 - phase) * 0.23).min(1.85) * flow * tail - (v - side * center).abs());
        }
    }
    if depth < 0.0 {
        return None;
    }
    let h = depth + 0.38 * (drag * 0.91 + v * 0.67 + t * 0.54).cos() + 0.2 * (v * 2.36 + drag * 0.36 - t).sin();
    let stops = [0.17, 0.85, 1.62, 1.62, 2.6, 3.62, 4.43];
    let mut level = stops.partition_point(|&edge| h >= edge);
    if open && along < 10.0 && r < 1.22 {
        level = level.max(if along < 5.0 { 6 } else { 5 });
    }
    if open && along < 5.0 {
        level = level.max(2);
    }
    if r < 0.75 + 0.44 * (0.4 * drag + t * 0.64).sin() && along > 4.0 && drag > 0.0 && drag < 37.0 {
        level = level.max(6);
    }
    if !open && along < 10.0 {
        level = level.min(if along > 4.0 { 4 } else { 2 });
    }
    Some(level)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breath_leaves_the_mouth_and_clears_after_impact() {
        let set = SpriteSet::shared();
        let unit = set.units.iter().find(|s| s.name == "salamander").unwrap();
        let mouth = (40.0, 80.0);
        let target = (160.0, 80.0);
        let cam = Camera { x: 0, y: 0 };
        let launch = |rate| Flame::launch(set, unit, mouth, 10, rate, |_| 42).unwrap();
        let flame = launch(10.0 / 24.0);
        assert_eq!(flame.open, 5);
        assert_eq!(launch(20.0 / 24.0).open, 3);
        let mut fb = Framebuffer::new();
        for tick in 0..=14 {
            fb.px.fill(0);
            if tick < 10 {
                flame.draw(&mut fb, cam, target, tick, 0.0..=1.0);
            } else {
                flame.tail(&mut fb, cam, target, tick - 10, 0.0..=1.0);
            }
            assert_eq!(fb.px[80 * FB_W + 40] == 42, tick < 5, "mouth at tick {tick}");
            assert_eq!(fb.px.contains(&42), tick < 14, "stream at tick {tick}");
        }
        // Only what's seen of it is drawn.
        fb.px.fill(0);
        flame.draw(&mut fb, cam, target, 9, 0.5..=1.0);
        assert!((0..FB_W * 200).all(|i| fb.px[i] == 0 || i % FB_W >= 100) && fb.px.contains(&42));
    }
}

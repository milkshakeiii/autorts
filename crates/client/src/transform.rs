//! The pixel-effect transformation: how a unit is drawn while it turns into another
//! kind of unit.
//!
//! Henry, 2026-12-14, on the robots: "i'm thinking we'll want a procedural pixel-effect
//! transformation from any unit into any other unit, which will look like a special effect
//! of course not an animation. since this animated transformation isn't working, let's
//! stick to ground-to-flying being our only type of special transformation (since it covers
//! jumping too)". So a flier's own take-off and landing are drawn, and every other change
//! of unit is this effect, made from the two pictures' own pixels, so it works for any
//! pair of units in any facing.
//!
//! Of three looks (a whirl, a sweep of a glowing line, a dissolve through a glow), Henry
//! picked the whirl: "i'll take whirl for now, but it should use the team's color instead
//! of always being blue". Each pixel of the old picture lifts off, turns round the unit's
//! upright axis (the far side of the circle a little higher up, as the ground is seen),
//! glowing in its side's team colour, and settles into a place in the new picture. The
//! pixels are paired by rank, top to bottom and left to right in each picture's own box,
//! so tops go to tops; where one picture has more pixels, some of the other's split or
//! merge on the way.
//!
//! *Claude's choices:* the whirl takes 1.5 s (`WHIRL`), as in the GIFs Henry saw. A shorter
//! transformation plays it faster. A longer one (a one-way change takes the new form's
//! build time) lifts off and settles at the whirl's own pace and keeps whirling in between,
//! turning as fast as it does mid-way. Each pixel leaves up to 0.45 s after the first.

use std::f32::consts::{PI, TAU};

use crate::palette::{self, Index, Palette};
use crate::present::{FB_W, Framebuffer};
use crate::view::{VIEW_H, VIEW_W};

/// One pixel of a picture: where it is from the picture's top left, and the palette entry
/// it's drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pixel {
    pub x: i32,
    pub y: i32,
    pub i: Index,
}

/// The whirl's own length, in ticks (1.5 s).
pub const WHIRL: u32 = 36;
/// How fast a held whirl turns, in radians a tick: as fast as the whirl turns mid-way at
/// its own pace.
const SPIN: f32 = 0.37;
/// Of the whirl's time, how much later than the first a pixel may leave, and how long each
/// is on its way.
const STAGGER: f32 = 0.3;
const FLIGHT: f32 = 0.7;

/// Each pixel of the old picture paired with one of the new picture's, by rank: top to
/// bottom in twenty bands and left to right, each picture's pixels in its own box. There
/// are as many pairs as the larger picture has pixels. Empty if either has none.
pub fn pair(from: &[Pixel], into: &[Pixel]) -> Vec<(Pixel, Pixel)> {
    if from.is_empty() || into.is_empty() {
        return Vec::new();
    }
    let order = |s: &[Pixel]| {
        let (x0, x1) = (s.iter().map(|p| p.x).min().unwrap(), s.iter().map(|p| p.x).max().unwrap());
        let (y0, y1) = (s.iter().map(|p| p.y).min().unwrap(), s.iter().map(|p| p.y).max().unwrap());
        let mut keyed: Vec<(i32, f32, Pixel)> = s
            .iter()
            .map(|&p| {
                let band = ((p.y - y0) as f32 / (y1 - y0).max(1) as f32 * 20.0).floor() as i32;
                (band, (p.x - x0) as f32 / (x1 - x0).max(1) as f32, p)
            })
            .collect();
        keyed.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        keyed.into_iter().map(|k| k.2).collect::<Vec<_>>()
    };
    let (a, b) = (order(from), order(into));
    let n = a.len().max(b.len());
    (0..n).map(|k| (a[k * a.len() / n], b[k * b.len() / n])).collect()
}

/// How far through its whirl a transformation `done` ticks into `total` is (0 to 1), and how
/// much further round than that its pixels have turned while it held.
fn moment(done: u32, total: u32) -> (f32, f32) {
    let (s, total, w) = (done as f32, total.max(1) as f32, WHIRL as f32);
    if total <= w {
        return (s / total, 0.0);
    }
    // Whole turns, so the pixels settle where the whirl would have put them.
    let held = TAU * ((total - w) * SPIN / TAU).round();
    if s <= w / 2.0 {
        (s / w, 0.0)
    } else if s >= total - w / 2.0 {
        (1.0 - (total - s) / w, held)
    } else {
        (0.5, held * (s - w / 2.0) / (total - w))
    }
}

/// A number from 0 to 1 for a few small numbers, the same each time.
fn hash01(x: u32, y: u32, salt: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393).wrapping_add(y.wrapping_mul(668_265_263)).wrapping_add(salt.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) as f64 / 4_294_967_296.0) as f32
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A side's glow: its team colour, tints of it 0.35 and 0.65 of the way to white, and white.
/// The first three are in the player band's entries (`palette::PLAYER_BAND`), four a side,
/// which nothing else in a match draws in.
pub fn glow(side: usize) -> [Index; 4] {
    let first = palette::PLAYER_BAND + 4 * side as Index;
    [first, first + 1, first + 2, palette::WHITE]
}

/// Sets a side's glow's colours (`glow`) from its team colour.
pub fn set_glow(pal: &mut Palette, side: usize, team: [u8; 3]) {
    let g = glow(side);
    for (k, tint) in [0.0, 0.35, 0.65].into_iter().enumerate() {
        pal.set(g[k], team.map(|v| (v as f32 + (255.0 - v as f32) * tint).round() as u8));
    }
}

/// The glow's entry at a level from 0 to 1, of a side's `glow`.
fn glow_at(glow: &[Index; 4], level: f32) -> Index {
    match (level * 5.0).round() as i32 {
        ..=2 => glow[0],
        3 => glow[1],
        4 => glow[2],
        _ => glow[3],
    }
}

/// Draws a transformation `done` ticks into `total` as the whirl, clipped to the map view:
/// the old picture's top left at `from`, the new one's at `into`, both on screen, turning
/// round the upright line at screen x `axis` (the unit's ground point), glowing in `glow`
/// (`glow_at`).
pub fn draw(fb: &mut Framebuffer, pairs: &[(Pixel, Pixel)], from: (i32, i32), into: (i32, i32), axis: f32, done: u32, total: u32, glow: &[Index; 4]) {
    let (t, held) = moment(done, total);
    for (k, &(p, q)) in pairs.iter().enumerate() {
        let k = k as u32;
        let u = ((t - hash01(k, 7, 0) * STAGGER) / FLIGHT).clamp(0.0, 1.0);
        let (px, py) = ((from.0 + p.x) as f32, (from.1 + p.y) as f32);
        let (qx, qy) = ((into.0 + q.x) as f32, (into.1 + q.y) as f32);
        let (x, y, i) = if u <= 0.0 {
            (px, py, p.i)
        } else if u >= 1.0 {
            (qx, qy, q.i)
        } else {
            let e = ease(u);
            let (a0, a1) = (if px >= axis { 0.0 } else { PI }, if qx >= axis { 0.0 } else { PI });
            let turns = if a0 == a1 { 1.0 } else { 1.5 };
            let ang = a0 + TAU * turns * e + held;
            let lift = (PI * u).sin();
            let rad = (px - axis).abs() + ((qx - axis).abs() - (px - axis).abs()) * e + 5.0 * lift;
            let x = axis + rad * ang.cos();
            let y = py + (qy - py) * e - rad * ang.sin() * 0.35 - 4.0 * lift;
            let i = if u < 0.12 {
                p.i
            } else if u > 0.88 {
                q.i
            } else {
                let sparkle = if hash01(k, (u * 9.0) as u32, 0) < 0.15 { 0.15 } else { 0.0 };
                glow_at(glow, 0.35 + 0.5 * (PI * (u - 0.12) / 0.76).sin() + sparkle)
            };
            (x, y, i)
        };
        let (sx, sy) = (x.round() as i32, y.round() as i32);
        if (0..VIEW_W).contains(&sx) && (0..VIEW_H).contains(&sy) {
            fb.px[sy as usize * FB_W + sx as usize] = i;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: i32, h: i32, i: Index) -> Vec<Pixel> {
        (0..h).flat_map(|y| (0..w).map(move |x| Pixel { x, y, i })).collect()
    }

    /// Every pixel of both pictures is in a pair, tops with tops.
    #[test]
    fn pairs_take_in_every_pixel_of_both_pictures() {
        let (a, b) = (picture(10, 30, 100), picture(24, 8, 200));
        let pairs = pair(&a, &b);
        assert_eq!(pairs.len(), 300);
        for p in &a {
            assert!(pairs.iter().any(|(f, _)| f == p));
        }
        for p in &b {
            assert!(pairs.iter().any(|(_, t)| t == p));
        }
        assert_eq!((pairs[0].0.y, pairs[0].1.y), (0, 0));
        assert_eq!((pairs[299].0.y, pairs[299].1.y), (29, 7));
        assert!(pair(&a, &[]).is_empty());
    }

    /// Before it starts the old picture shows, at the end the new one does, and mid-way every
    /// pixel is in the air, glowing.
    #[test]
    fn the_whirl_goes_from_the_old_picture_through_the_glow_to_the_new() {
        let (a, b) = (picture(10, 30, 100), picture(24, 8, 200));
        let pairs = pair(&a, &b);
        let glow = [8, 9, 10, 1];
        let shown = |done: u32, total: u32| {
            let mut fb = Framebuffer::new();
            draw(&mut fb, &pairs, (100, 100), (93, 122), 105.0, done, total, &glow);
            fb
        };
        let count = |fb: &Framebuffer, i: Index| fb.px.iter().filter(|&&c| c == i).count();
        let start = shown(0, WHIRL);
        assert_eq!(count(&start, 100), 300);
        assert_eq!(start.get(100, 100), 100);
        let end = shown(WHIRL, WHIRL);
        assert_eq!(count(&end, 200), 24 * 8);
        assert_eq!(count(&end, 100), 0);
        let mid = shown(WHIRL / 2, WHIRL);
        assert_eq!(count(&mid, 100) + count(&mid, 200), 0);
        assert!(mid.px.iter().all(|&c| c == 0 || glow.contains(&c)));
        // On the way it glows in the team colour, its two tints and white.
        let seen: Vec<usize> = glow.iter().map(|&g| (0..=WHIRL).map(|d| count(&shown(d, WHIRL), g)).sum()).collect();
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
    }

    /// A long transformation lifts off and settles at the whirl's own pace and whirls in
    /// between, still glowing, and settles where the whirl would have put each pixel.
    #[test]
    fn a_long_transformation_holds_its_whirl() {
        let total = 25 * 24;
        assert_eq!(moment(0, total), (0.0, 0.0));
        assert_eq!(moment(WHIRL / 4, total).0, 0.25);
        assert_eq!(moment(total / 2, total).0, 0.5);
        let (t, held) = moment(total - WHIRL / 4, total);
        assert_eq!(t, 0.75);
        assert!(held > 0.0 && (held / TAU - (held / TAU).round()).abs() < 1e-4, "whole turns: {held}");
        let mid = moment(total / 2, total).1;
        assert!(mid > 0.0 && mid < held);
        // While held, it keeps turning.
        let (a, b) = (picture(10, 30, 100), picture(24, 8, 200));
        let pairs = pair(&a, &b);
        let glow = [8, 9, 10, 1];
        let shown = |done: u32| {
            let mut fb = Framebuffer::new();
            draw(&mut fb, &pairs, (100, 100), (93, 122), 105.0, done, total, &glow);
            fb.px
        };
        assert_ne!(shown(200), shown(204));
        assert!(shown(300).iter().all(|&c| c != 100 && c != 200));
        let mut fb = Framebuffer::new();
        draw(&mut fb, &pairs, (100, 100), (93, 122), 105.0, total, total, &glow);
        assert_eq!(fb.px.iter().filter(|&&c| c == 200).count(), 24 * 8);
    }
}

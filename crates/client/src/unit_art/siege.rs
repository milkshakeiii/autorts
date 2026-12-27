//! The buried Megabeast launches its central spine. The simulation owns both endpoints
//! in time. The client bends the path and turns the crystal to follow its tangent.
use super::{Camera, Frame, Framebuffer, MatchArt, RangeInclusive, ShotArt, UnitSprites};

pub(super) const MISSILE: &str = "spire_missile";

#[derive(Clone, Copy)]
pub(super) struct Arc {
    pub apex: f32,
    pub vertical: f32,
}

impl Arc {
    /// Screen position, height above the ground and projected velocity per whole flight.
    fn sample(self, a: &ShotArt, t: f32) -> ((f32, f32), f32, (f32, f32)) {
        let (dx, dy) = (a.aim.0 - a.start.0, a.aim.1 - a.start.1);
        let vertical = (dy * dy / (dx * dx + dy * dy).max(1.0)).powi(2);
        let peak = self.apex + (self.vertical - self.apex) * vertical;
        let arc = 4.0 * t * (1.0 - t);
        let slope = 4.0 * (1.0 - 2.0 * t);
        // The spine leaves steeply, then pitches towards the target. A slight bend on
        // end-on shots lets the player see it turn over at the top.
        let bend = dy.signum() * vertical * peak * 0.19 - dx * (1.0 - vertical) * 0.155;
        // Soften long north/south shots at the ends so they still rise and fall.
        let ease = (1.0 - 136.0 / dy.abs().max(1.0)).max(0.0);
        let v = t + ease * t * (1.0 - t) * (2.0 * t - 1.0);
        let dv = 1.0 + ease * (6.0 * t * (1.0 - t) - 1.0);
        let height = a.lift + (a.rise - a.lift) * t + peak * arc;
        let point = (a.start.0 + dx * t + bend * arc, a.start.1 + dy * v - height);
        let tangent = (dx + bend * slope, dy * dv + a.lift - a.rise - peak * slope);
        (point, height, tangent)
    }

    pub(super) fn place<'a>(self, s: &'a UnitSprites, a: &ShotArt, t: f32) -> ((f32, f32), f32, &'a Frame) {
        let ((x, y), height, (vx, vy)) = self.sample(a, t);
        // Rows 0 and 1 flare on launch. Rows 2–5 shorten the crystal as it turns end-on.
        let n = s.siege_shot.len() / 6;
        let angle = vy.atan2(vx).rem_euclid(std::f32::consts::TAU);
        let facing = (angle * n as f32 / std::f32::consts::TAU).round() as usize % n;
        let row = if t < 0.1 { 0 } else if t < 0.22 { 1 } else {
            5 - (3.0 * (vx.hypot(vy) / 155.0).min(1.0)).round() as usize
        };
        ((x, y + height), height, &s.siege_shot[row * n + facing])
    }

    /// Sample the same curve behind the missile. Never draw a trail back into hidden fog.
    pub(super) fn trail(
        self, art: &MatchArt, fb: &mut Framebuffer, cam: Camera, a: &ShotArt, clock: u64,
        shown: &RangeInclusive<f32>,
    ) {
        let sparks = &art.set.units[art.projectiles[a.projectile].sprite].siege_spark;
        let u = a.gone(clock);
        for i in 0..20 {
            let t = u - 0.035 - (i * 13 % 20) as f32 * 0.008;
            if t < 0.0 || !shown.contains(&t) { continue; }
            let ((x, y), _, _) = self.sample(a, t);
            let dx = (i * 7 % 17) - 8;
            let dy = (i * i * 5 % 19) - 9;
            let k = if i % 5 == 0 { 1 + usize::from(t + 0.12 > u) } else { 0 };
            let f = &sparks[k];
            let left = (x - f.ax).round() as i32 - cam.x + dx;
            let top = (y - f.ay).round() as i32 - cam.y + dy;
            art.blit(fb, f, left, top, a.table);
        }
    }
}

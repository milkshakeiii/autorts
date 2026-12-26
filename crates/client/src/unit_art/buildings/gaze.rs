//! Stone Gaze. Both rays belong to the same attack. Only the simulation decides when it hits.
use super::*;

// Cell coordinates and whether the eye faces the camera. The last three views mirror the east.
const EYES: [[(i32, i32, bool); 2]; 8] = [
    [(34, 27, true), (61, 27, true)],
    [(44, 28, true), (65, 20, true)],
    [(54, 24, true), (54, 15, false)],
    [(58, 19, true), (42, 10, false)],
    [(34, 13, false), (61, 13, false)],
    [(37, 19, true), (53, 10, false)],
    [(41, 24, true), (41, 15, false)],
    [(51, 28, true), (30, 20, true)],
];

pub(super) const CENTRES: [Point; 8] = {
    let mut out = [(0, 0); 8];
    let mut i = 0;
    while i < 8 {
        let [a, b] = EYES[i];
        out[i] = ((a.0 + b.0) / 2 - 48, (a.1 + b.1) / 2 - 100);
        i += 1;
    }
    out
};

// The head stays still during a shot. Clip the far ray to the silhouette of its facing.
fn silhouettes(sheet: &Sheet) -> &'static [Vec<bool>; 8] {
    static MASK: OnceLock<[Vec<bool>; 8]> = OnceLock::new();
    MASK.get_or_init(|| {
        std::array::from_fn(|row| {
            let mut solid = vec![false; 96 * 120];
            for p in &sheet.body[row * FRAMES] {
                solid[(p.y + 100) as usize * 96 + (p.x + 48) as usize] = true;
            }
            solid
        })
    })
}

/// The beam's colours: red, orange, yellow, cream and white.
pub(super) const HEAT: [Rgb; 5] = [[220, 50, 40], [255, 132, 24], [250, 221, 24], [255, 246, 188], [250; 3]];

/// Draws what's in `shows` of the rays, from 0 at the eyes to 1 at the target (`fog::shows`).
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    fb: &mut Framebuffer, cam: Camera, shot: &TowerShot, tick: u64, aligned: bool, sheet: &Sheet, heat: [Index; 5],
    shows: std::ops::RangeInclusive<f32>,
) {
    let [red, orange, yellow, cream, white] = heat;
    let (cx, cy) = CENTRES[shot.row];
    let (left, top) = (shot.from.0 - cam.x - cx - 48, shot.from.1 - cam.y - cy - 100);
    let end = (shot.to.0 - cam.x, shot.to.1 - cam.y);
    let mut put = |x, y, ink| {
        if (0..VIEW_W).contains(&x) && (0..VIEW_H).contains(&y) {
            fb.px[y as usize * FB_W + x as usize] = ink;
        }
    };
    let age = tick.saturating_sub(shot.arrives) * TOWER_FPS as u64 / TICKS_PER_SECOND as u64;
    let beam = (tick - shot.launched) * TOWER_FPS as u64 / TICKS_PER_SECOND as u64;
    // Let the two tips reach the body together. Hold through the first few impact frames.
    if tick < shot.arrives || (aligned && (beam < 10 || age < 5)) {
        let solid = &silhouettes(sheet)[shot.row];
        let rays = EYES[shot.row].map(|(x, y, near)| {
            let start = (left + x, top + y);
            let points = line(start, end);
            let elapsed = tick - shot.launched;
            let span = (shot.arrives - shot.launched).max(1);
            let len = 1 + (points.len() - 1) * elapsed.min(span) as usize / span as usize;
            let steep = (end.1 - start.1).abs() > (end.0 - start.0).abs();
            (points, len, steep, near)
        });
        // Draw both cores last so the edges cannot overwrite either one at the convergence.
        for (width, ink) in [(2, red), (1, orange), (0, if beam % 3 == 2 { cream } else { white })] {
            if width == 2 && beam >= 8 {
                continue;
            }
            for (points, len, steep, near) in &rays {
                // A destroyed or retargeted tower no longer feeds the beams.
                let begin = if aligned { 0 } else { len.saturating_sub(10) };
                let last = (points.len() - 1).max(1) as f32;
                for (_, &(x, y)) in points[..*len].iter().enumerate().skip(begin).filter(|(k, _)| shows.contains(&(*k as f32 / last))) {
                    for d in -width..=width {
                        let (x, y) = if *steep { (x + d, y) } else { (x, y + d) };
                        let (u, v) = (x - left, y - top);
                        if !near && (0..96).contains(&u) && (0..120).contains(&v) && solid[(v * 96 + u) as usize] {
                            continue;
                        }
                        put(x, y, ink);
                    }
                }
            }
        }
    }
    if tick < shot.arrives || !shows.contains(&1.0) {
        return;
    }

    let Some(&r) = [4i32, 8, 6, 4, 5, 4, 4, 3, 2, 1].get(age as usize) else { return };
    for y in -2 * r..=2 * r {
        for x in -2 * r..=2 * r {
            let d = (x as f32).hypot(y as f32) + 1.6 * x.abs().min(y.abs()) as f32;
            let ink = if d < 0.8 * r as f32 {
                white
            } else if d < 1.2 * r as f32 {
                yellow
            } else if d < 1.65 * r as f32 {
                orange
            } else {
                continue;
            };
            put(end.0 + x, end.1 + y, ink);
        }
    }
    for i in 0..16 {
        let t = age as i32 - if i < 8 { 0 } else { i % 5 };
        if !(1..7).contains(&t) {
            continue;
        }
        let angle = 2.4 * i as f32;
        let d = (2 + t * (2 + i % 3)) as f32;
        let x = end.0 + (angle.cos() * d) as i32;
        let y = end.1 + (angle.sin() * d * 0.75) as i32 + t * t / 6 - t;
        put(x, y, if t < 3 { cream } else { orange });
        put(x, y + 1, if t < 3 { yellow } else { red });
    }
}

//! Aim at a painted pixel of the sprite. World positions and hit tests stay in the simulation.
use super::*;
use std::cell::RefCell;

type Point = (i32, i32);

// First try the same ground-relative pixel throughout a walk or wingbeat.
// Cache pose-specific corrections (a lunge, takeoff, etc.) by atlas rectangle.
#[derive(Default)]
pub(super) struct Targets {
    steady: RefCell<BTreeMap<(usize, bool, bool, usize), Point>>,
    poses: RefCell<BTreeMap<(usize, usize), Point>>,
}

fn local(f: &Frame, p: Point) -> Point {
    (p.0 + f.ax.round() as i32, p.1 + f.ay.round() as i32)
}

fn solid(set: &SpriteSet, f: &Frame, (x, y): Point) -> bool {
    (x as usize) < f.w && (y as usize) < f.h && set.pixel(f, x as usize, y as usize) != 0
}

fn steady(set: &SpriteSet, k: &KindArt, face: usize) -> Point {
    let s = &set.units[k.sprite];
    let cycle = if k.dug_in { &s.dug_in[face] } else if k.air { &s.fly[face] } else { &s.walk[face] };
    let f = if k.air || k.dug_in { cycle.first().unwrap_or(&s.stand[face]) } else { &s.stand[face] };
    let relative = |x: usize, y: usize| (x as i32 - f.ax.round() as i32, y as i32 - f.ay.round() as i32);
    interior(f.w, f.h, |x, y| {
        set.pixel(f, x, y) != 0 && cycle.iter().all(|frame| solid(set, frame, local(frame, relative(x, y))))
    })
    .or_else(|| interior(f.w, f.h, |x, y| set.pixel(f, x, y) != 0))
    .map_or((0, 0), |(x, y)| relative(x, y))
}

impl Targets {
    fn pixel(&self, set: &SpriteSet, k: &KindArt, face: usize, f: &Frame) -> Point {
        *self.poses.borrow_mut().entry((f.x, f.y)).or_insert_with(|| {
            let p = *self.steady.borrow_mut().entry((k.sprite, k.air, k.dug_in, face)).or_insert_with(|| steady(set, k, face));
            let q = local(f, p);
            if solid(set, f, q) {
                return q;
            }
            interior(f.w, f.h, |x, y| set.pixel(f, x, y) != 0).map_or(q, |(x, y)| (x as i32, y as i32))
        })
    }
}

impl MatchArt {
    pub(super) fn body_pixel(&self, l: &Look) -> Point {
        let f = self.frame(l);
        let (x, y) = self.targets.pixel(self.set, &self.kinds[l.kind], l.facing, f);
        // Round the top left exactly as the sprite blit does, including fractional movement.
        ((l.pos.0 - f.ax).round() as i32 + x, (l.pos.1 - f.ay).round() as i32 + y)
    }

    pub(super) fn target_pixel(&self, g: &Game, t: Target) -> Option<Point> {
        match t {
            Target::Unit(id) => self.looks.get(&id).map(|l| self.body_pixel(l)),
            Target::Building(id) => Some(self.buildings.target_pixel(g, g.building(id)?)),
        }
    }
}

// Weight opaque pixels by squared distance from the silhouette edge. Thin
// appendages have little influence. Snap back inside the body if the mean
// falls in a gap between legs or wings.
pub(super) fn interior(w: usize, h: usize, solid: impl Fn(usize, usize) -> bool) -> Option<(usize, usize)> {
    let pitch = w + 2;
    let mut d = vec![0u32; pitch * (h + 2)];
    for y in 0..h {
        for x in 0..w {
            if solid(x, y) {
                let i = (y + 1) * pitch + x + 1;
                d[i] = 1 + d[i - 1].min(d[i - pitch]);
            }
        }
    }
    let (mut sum, mut sx, mut sy, mut peak) = (0u64, 0u64, 0u64, 0);
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = (y + 1) * pitch + x + 1;
            if d[i] == 0 {
                continue;
            }
            let depth = d[i].min(1 + d[i + 1].min(d[i + pitch]));
            d[i] = depth;
            peak = peak.max(depth);
            let weight = u64::from(depth).pow(2);
            sum += weight;
            sx += weight * x as u64;
            sy += weight * y as u64;
        }
    }
    if sum == 0 {
        return None;
    }
    let (x, y) = (((sx + sum / 2) / sum) as usize, ((sy + sum / 2) / sum) as usize);
    let inside = peak.div_ceil(2);
    if d[(y + 1) * pitch + x + 1] >= inside {
        return Some((x, y));
    }
    d.iter()
        .enumerate()
        .filter(|(_, v)| **v >= inside)
        .map(|(i, _)| (i % pitch - 1, i / pitch - 1))
        .min_by_key(|&(a, b)| a.abs_diff(x).pow(2) + b.abs_diff(y).pow(2))
}

#[test]
fn targets_stay_inside_every_live_pose_and_steady_through_walks_and_wingbeats() {
    let set = SpriteSet::shared();
    let cache = Targets::default();
    for (sprite, s) in set.units.iter().enumerate() {
        for air in [false, true] {
            if (air && !s.flies()) || (!air && !s.walks()) {
                continue;
            }
            let k = KindArt { sprite, air, dug_in: false, skins: [None; 2], table: [0; 2], ring: (0, 0) };
            for face in 0..8 {
                let p = steady(set, &k, face);
                let cycle = if air { &s.fly[face] } else { &s.walk[face] };
                let moves = if air {
                    [&s.air_attack, &s.air_melee, &s.air_special, &s.air_work, &s.land]
                } else {
                    [&s.attack, &s.melee, &s.special, &s.work, &s.jump]
                };
                for f in cycle.iter().chain((!air).then_some(&s.stand[face])) {
                    let q = cache.pixel(set, &k, face, f);
                    assert!(solid(set, f, q), "{} air={air} face {face}", s.name);
                    assert_eq!(q, local(f, p), "{} air={air} face {face}", s.name);
                }
                for f in moves.into_iter().flat_map(|a| &a[face]) {
                    if f.w == 0 || f.h == 0 {
                        continue;
                    }
                    let q = cache.pixel(set, &k, face, f);
                    assert!(solid(set, f, q), "{} air={air} face {face} at {q:?}", s.name);
                }
            }
        }
    }
}

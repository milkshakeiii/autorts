//! Work tools have a contact point on the job, separate from the worker's feet.
//! They are light projections, so only the worker enters the shadow pass.
use super::*;
use crate::sprites::WorkTool;

type Point = (i32, i32);

// Choose a cyan facet on the near side of the crystals. Looking north,
// pick the right edge so the tool peeks out from behind the worker.
fn patch_contacts(set: &SpriteSet, stage: usize) -> [Point; 8] {
    let f = set.prop(PATCHES[stage]).expect("matter sprite");
    let (left, top) = crate::view::patch_at(f, 0, 0);
    let sides = [(0, -8), (-6, -5), (-7, 0), (-6, 5), (8, 6), (6, 5), (7, 0), (6, -5)];
    sides.map(|(dx, dy)| {
        let x = f.w as i32 * (10 + dx) / 20;
        let y = f.h as i32 * (10 + dy) / 20;
        let mut best = (i32::MAX, (x, y));
        for row in 0..f.h {
            for col in 0..f.w {
                if !matches!(set.pixel(f, col, row), palette::MATTER | palette::MATTER_EDGE) {
                    continue;
                }
                let (a, b) = (col as i32, row as i32);
                best = best.min(((a - x).pow(2) + (b - y).pow(2), (a, b)));
            }
        }
        let (_, (x, y)) = best;
        (left + x, top + y)
    })
}

// Prefer the closest part of the foundation, a little inside its perimeter.
fn edge((x, y, w, h): (i32, i32, i32, i32), worker: Point) -> Point {
    let inset = 5;
    (
        worker.0.clamp(x * TILE_PX + inset, (x + w) * TILE_PX - inset),
        worker.1.clamp(y * TILE_PX + inset, (y + h) * TILE_PX - inset),
    )
}

impl MatchArt {
    fn work_site(&self, g: &Game, id: u32, worker: Point, face: usize) -> Option<Point> {
        match g.tasks.get(&id)? {
            Task::Gather { node: Some(n), .. } => {
                let node = g.nodes.get(*n)?;
                if node.resource != Resource::Matter || self.ground.is_none() {
                    return Some(edge(node.rect, worker));
                }
                let (x, y, w, h) = node.rect;
                let tx = worker.0.div_euclid(TILE_PX).clamp(x, x + w - 1);
                let ty = worker.1.div_euclid(TILE_PX).clamp(y, y + h - 1);
                let stage = patch_stage(g.matter_per_patch_milli, node.remaining_milli);
                let contacts = self.patch_contacts.get(stage)?;
                let (dx, dy) = contacts.get_or_init(|| patch_contacts(self.set, stage))[face];
                Some((tx * TILE_PX + dx, ty * TILE_PX + dy))
            }
            Task::Constructing { building } => {
                let b = g.building(*building)?;
                let k = &g.building_kinds[b.kind];
                Some(edge((b.x, b.y, k.w, k.h), worker))
            }
            _ => None,
        }
    }

    pub(super) fn draw_work_tool(
        &self,
        fb: &mut Framebuffer,
        g: &Game,
        cam: Camera,
        u: &autorts_sim::world::Unit,
        face: usize,
        table: usize,
        tool: &WorkTool,
    ) {
        let (x, y) = px(u.pos);
        let worker = (x.round() as i32, y.round() as i32);
        let Some((tx, ty)) = self.work_site(g, u.id, worker, face) else {
            return;
        };
        let (tx, ty) = (tx - cam.x, ty - cam.y);
        let (start, shades) = &colours().team;
        if shades.len() >= 3 {
            let first = *start + shades.len() - 3;
            let lights = std::array::from_fn(|i| self.tables[table][first + i]);
            tool.draw_link(fb, (worker.0 - cam.x, worker.1 - cam.y), (tx, ty), lights);
        }
        self.blit(
            fb,
            &tool.frame,
            tx - tool.frame.ax as i32,
            ty - tool.frame.ay as i32,
            table,
        );
    }
}

impl WorkTool {
    /// Draw only the short link between the two sprites, in the worker's team colours.
    pub(crate) fn draw_link(&self, fb: &mut Framebuffer, worker: Point, target: Point, lights: [Index; 3]) {
        let (ax, ay) = (worker.0 + self.source.0, worker.1 + self.source.1);
        let dx = target.0 + self.grip.0 - ax;
        let dy = target.1 + self.grip.1 - ay;
        let n = dx.abs().max(dy.abs());
        if !(4..=128).contains(&n) {
            return;
        }
        let mut dot = |s: i32, colour| {
            let (x, y) = (ax + dx * s / n, ay + dy * s / n);
            if (0..VIEW_W).contains(&x) && (0..VIEW_H).contains(&y) {
                fb.px[y as usize * FB_W + x as usize] = colour;
            }
        };
        dot(2, lights[2]);
        for i in (6 + (self.phase as i32 * 2) % 8..n - 2).step_by(8) {
            for (j, colour) in lights.into_iter().enumerate() {
                dot(i + j as i32, colour);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contacts_land_on_visible_crystal_pixels_from_every_direction() {
        let set = SpriteSet::shared();
        for (stage, name) in PATCHES.iter().take(3).enumerate() {
            let patch = set.prop(name).unwrap();
            let (left, top) = crate::view::patch_at(patch, 0, 0);
            for (x, y) in patch_contacts(set, stage) {
                let (col, row) = ((x - left) as usize, (y - top) as usize);
                assert!(col < patch.w && row < patch.h);
                assert!(matches!(
                    set.pixel(patch, col, row),
                    palette::MATTER | palette::MATTER_EDGE
                ));
            }
        }
    }

    #[test]
    fn rider_strikes_at_the_job_and_stops_projecting_when_it_ends() {
        use autorts_sim::data::{Faction, TERRAN_TOML};
        let mut ours = Faction::parse(include_str!("../../../../data/teams/skyfleet.toml")).unwrap();
        let mut theirs = Faction::parse(TERRAN_TOML).unwrap();
        for unit in ours.units.iter_mut().chain(theirs.units.iter_mut()) {
            unit.start_count = 0;
        }
        ours.units.iter_mut().find(|u| u.id == "tender").unwrap().sprite = "tetra_rider_air".into();
        let mut g = Game::on_demo_map_with(vec![ours, theirs], &[0, 1]);
        let kind = g.unit_kind_index(0, "tender").unwrap();
        let n = g.nodes.iter().position(|n| n.resource == Resource::Matter).unwrap();
        let (x, y, ..) = g.nodes[n].rect;
        let at = Pos::tile_center(x, y);
        let id = g.spawn_unit(1, kind, Pos::new(at.x + 44 * SUB, at.y));
        let mut art = MatchArt::new(&g);
        g.tasks.insert(
            id,
            Task::Gather {
                resource: Resource::Matter,
                node: Some(n),
                phase: GatherPhase::Working { ticks_left: 70 },
            },
        );
        for _ in 0..11 {
            g.world.tick += 1;
            art.update(&g);
        }
        let look = &art.looks[&id];
        assert_eq!(look.facing, 6);
        let f = art.frame(look);
        assert_eq!(art.set.work_tools[&(f.x, f.y)].phase, 4);
        let cam = Camera {
            x: at.x / SUB - 100,
            y: at.y / SUB - 100,
        };
        let mut fb = Framebuffer::new();
        art.draw(&mut fb, &g, cam, None, &[]);
        let (tx, ty) = art.work_site(&g, id, (at.x / SUB + 44, at.y / SUB), 6).unwrap();
        let at_pixel = |fb: &Framebuffer| fb.px[(ty - cam.y) as usize * FB_W + (tx - cam.x) as usize];
        assert_ne!(at_pixel(&fb), 0);
        g.tasks.remove(&id);
        g.world.tick += 1;
        art.update(&g);
        fb.px.fill(0);
        art.draw(&mut fb, &g, cam, None, &[]);
        assert_eq!(at_pixel(&fb), 0);
    }

    #[test]
    fn a_tool_reaches_the_near_side_or_corner_of_a_foundation() {
        let t = TILE_PX;
        let rect = (2, 3, 4, 2);
        assert_eq!(edge(rect, (0, 4 * t)), (2 * t + 5, 4 * t));
        assert_eq!(edge(rect, (8 * t, 6 * t)), (6 * t - 5, 5 * t - 5));
    }
}

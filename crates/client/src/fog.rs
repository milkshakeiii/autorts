//! **The fog of war**, as a player sees it: how lit each spot of the map is, and what stands
//! where the player can't see now.
//!
//! Henry, 2026-12-26: "We should improve the way the fog of war looks. It is just square edges
//! currently, we should make them slightly less harsh. And the darkest level is totally dark.
//! Usually in RTSs the darkest level is not totally dark because the map layout is not secret."
//!
//! There are three levels: what the player sees now, as it is; what they've seen before,
//! dimmer; and what they never have, dimmer still. The light runs smoothly from one to the
//! next over about a tile, and goes up or down over a third of a second as tiles come into
//! sight and out of it. *Claude's draft*, the numbers too.
//!
//! The map's layout isn't secret: its ground, cliffs and water, and the matter and energy it
//! began with. What's happened since is, so what's drawn out of sight is what the player last
//! saw there (`Seen`): the enemy's buildings as they were then, or none if they never saw
//! them, and each resource as full as it was then.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use autorts_sim::combat::Target;
use autorts_sim::game::{Building, Game};
use autorts_sim::map::TILE_PX;

use crate::present::{FB_W, Framebuffer, LIT};
use crate::unit_art::buildings::{Buildings, Pose};
use crate::view::{Camera, VIEW_H, VIEW_W};

/// How lit ground is that the player has seen and can't see now, of `LIT`.
pub const REMEMBERED: u8 = 140;
/// How lit ground is that the player has never seen.
pub const UNSEEN: u8 = 92;
/// How far a tile's light goes toward what it should be, each tick: from unseen to lit in under
/// half a second, from remembered in a third.
const PER_TICK: u32 = 16;

/// An enemy's building as a player last saw it.
pub(crate) struct Glimpse {
    pub building: Building,
    /// When, and which of its pictures it showed then: it stands still in the player's memory.
    pub tick: u64,
    pub pose: Option<Pose>,
}

/// A resource as a player last saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NodeSeen {
    pub remaining_milli: u64,
    /// Whether a building stood on it.
    pub built: bool,
}

/// What one player knows of the map.
pub(crate) struct Seen {
    player: u8,
    /// How lit each tile is, row by row.
    light: Vec<u8>,
    /// The other side's buildings, by their ids.
    buildings: BTreeMap<u32, Glimpse>,
    /// Each of the game's nodes.
    nodes: Vec<NodeSeen>,
}

/// What each player knows of the map. It's only for drawing: the bots keep their own
/// (`autorts_bot`'s `intel`), and the game never asks.
pub(crate) struct Fog {
    sides: Vec<Seen>,
    width: i32,
}

impl Seen {
    /// Nothing seen yet. The resources are as they are now, as the match begins: how much a
    /// map starts with is no secret.
    fn new(g: &Game, art: &Buildings, player: u8) -> Seen {
        let mut s = Seen {
            player,
            light: Vec::new(),
            buildings: BTreeMap::new(),
            nodes: g.nodes.iter().map(|n| NodeSeen { remaining_milli: n.remaining_milli, built: false }).collect(),
        };
        s.look(g, art);
        s.light = s.wanted(g).collect();
        s
    }

    /// How lit each tile should be.
    fn wanted<'a>(&self, g: &'a Game) -> impl Iterator<Item = u8> + use<'a> {
        let (w, h, player) = (g.world.map.width() as i32, g.world.map.height() as i32, self.player);
        (0..h).flat_map(move |y| (0..w).map(move |x| if g.visible(player, x, y) { LIT } else if g.explored(player, x, y) { REMEMBERED } else { UNSEEN }))
    }

    /// Takes in what the player can see now.
    fn look(&mut self, g: &Game, art: &Buildings) {
        let player = self.player;
        let sees = |(x, y, w, h): (i32, i32, i32, i32)| (y..y + h).any(|ty| (x..x + w).any(|tx| g.visible(player, tx, ty)));
        // (One that's gone is remembered until its place is seen without it.)
        self.buildings.retain(|&id, seen| {
            let (b, k) = (&seen.building, &g.building_kinds[seen.building.kind]);
            g.building(id).is_some() || !sees((b.x, b.y, k.w, k.h))
        });
        for b in g.buildings.iter().filter(|b| b.owner != player && g.can_see(player, Target::Building(b.id))) {
            self.buildings.insert(b.id, Glimpse { building: b.clone(), tick: g.world.tick, pose: art.pose(g, b) });
        }
        for (i, (seen, n)) in self.nodes.iter_mut().zip(&g.nodes).enumerate() {
            if sees(n.rect) {
                *seen = NodeSeen { remaining_milli: n.remaining_milli, built: n.building.is_some() };
            } else if seen.built && n.building.is_none() && !self.buildings.values().any(|b| b.building.node == Some(i)) {
                // It was the player's own, and they know it's gone.
                seen.built = false;
            }
        }
    }

    /// The other side's buildings the player can't see now but has seen, as they were.
    pub fn remembered<'a>(&'a self, g: &'a Game) -> impl Iterator<Item = &'a Glimpse> {
        self.buildings.values().filter(|s| !g.can_see(self.player, Target::Building(s.building.id)))
    }
}

/// The buildings to draw: those standing that the player can see (every one, with nobody
/// looking), then those they remember, with how.
pub(crate) fn buildings<'a>(g: &'a Game, seen: Option<&'a Seen>) -> impl Iterator<Item = (&'a Building, Option<&'a Glimpse>)> {
    let now = g.buildings.iter().filter(move |b| seen.is_none_or(|s| b.owner == s.player || g.can_see(s.player, Target::Building(b.id))));
    now.map(|b| (b, None)).chain(seen.into_iter().flat_map(|s| s.remembered(g)).map(|s| (&s.building, Some(s))))
}

/// A resource of the game's list, as it is or as the player last saw it.
pub(crate) fn node(g: &Game, seen: Option<&Seen>, i: usize) -> NodeSeen {
    let n = &g.nodes[i];
    seen.map_or(NodeSeen { remaining_milli: n.remaining_milli, built: n.building.is_some() }, |s| s.nodes[i])
}

/// Who fired a shot, whose it is, and at what.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ends {
    pub owner: u8,
    pub from: Target,
    pub to: Target,
}

/// How much of a shot's way over the ground shows to a player, from 0 where it left to 1 where
/// it's aimed: from the first of it over ground they see now to the last. The ends beyond would
/// point at whoever fired from out of sight, or at where the target went. What's between them
/// shows even over a cliff they can't see up; and so does all of the way from a shooter they see,
/// or that was theirs, and to a target they see (it may be a building with its middle in the dark).
pub(crate) fn shows(g: &Game, player: Option<u8>, ends: Ends, from: (f32, f32), to: (f32, f32)) -> RangeInclusive<f32> {
    let Some(p) = player else { return 0.0..=1.0 };
    const STEPS: i32 = 64;
    let seen = |k: &i32| {
        let t = *k as f32 / STEPS as f32;
        let tile = |a: f32, b: f32| ((a + (b - a) * t) / TILE_PX as f32).floor() as i32;
        g.visible(p, tile(from.0, to.0), tile(from.1, to.1))
    };
    let (shooter, target) = (g.can_see(p, ends.from), g.can_see(p, ends.to));
    let first = if shooter || ends.owner == p { Some(0) } else { (0..=STEPS).find(seen).or(target.then_some(STEPS)) };
    let last = if target { Some(STEPS) } else { (0..=STEPS).rev().find(seen).or(shooter.then_some(0)) };
    match (first, last) {
        (Some(first), Some(last)) => first as f32 / STEPS as f32..=last as f32 / STEPS as f32,
        _ => 1.0..=0.0,
    }
}

impl Fog {
    pub fn new(g: &Game, art: &Buildings) -> Fog {
        Fog { sides: g.players.iter().map(|p| Seen::new(g, art, p.id)).collect(), width: g.world.map.width() as i32 }
    }

    /// Catches up with the game, some ticks on.
    pub fn update(&mut self, g: &Game, art: &Buildings, ticks: u32) {
        let step = (PER_TICK * ticks).min(255) as u8;
        for s in &mut self.sides {
            s.look(g, art);
            let wanted = s.wanted(g);
            // A match opens in full light. (Its art is made before anyone has looked.)
            if s.light.iter().all(|&l| l == UNSEEN) {
                s.light = wanted.collect();
                continue;
            }
            for (light, want) in s.light.iter_mut().zip(wanted) {
                *light = if *light < want { light.saturating_add(step).min(want) } else { light.saturating_sub(step).max(want) };
            }
        }
    }

    pub fn of(&self, player: u8) -> &Seen {
        self.sides.iter().find(|s| s.player == player).expect("a player of the match")
    }

    /// How lit a tile is, for a player.
    pub fn light(&self, player: u8, x: i32, y: i32) -> u8 {
        self.of(player).light[(y * self.width + x) as usize]
    }

    /// Lays the fog over the camera's view of the map: over all that's drawn there so far, and
    /// nothing that's drawn there after.
    pub fn draw(&self, fb: &mut Framebuffer, cam: Camera, player: u8) {
        let light = &self.of(player).light;
        let (w, h) = (self.width, light.len() as i32 / self.width);
        // A spot's light is that of the nine tiles round it, each by how near its middle is (a
        // quadratic B-spline): smooth everywhere, with no corners.
        let near = |at: i32| {
            let t = (at.rem_euclid(TILE_PX) as f32 + 0.5) / TILE_PX as f32;
            [(1.0 - t) * (1.0 - t) / 2.0, 0.5 + t * (1.0 - t), t * t / 2.0]
        };
        let (x0, x1) = ((-cam.x).max(0), (w * TILE_PX - cam.x).min(VIEW_W));
        let (y0, y1) = ((-cam.y).max(0), (h * TILE_PX - cam.y).min(VIEW_H));
        if x0 >= x1 {
            return;
        }
        let across: Vec<[f32; 3]> = (0..TILE_PX).map(near).collect();
        let mut row = vec![0f32; w as usize];
        for sy in y0..y1 {
            let (wy, up) = (sy + cam.y, near(sy + cam.y));
            for (x, l) in row.iter_mut().enumerate() {
                *l = (0..3).map(|k| up[k as usize] * light[((wy / TILE_PX + k - 1).clamp(0, h - 1) * w) as usize + x] as f32).sum();
            }
            let to = sy as usize * FB_W;
            for tx in (x0 + cam.x) / TILE_PX..=(x1 - 1 + cam.x) / TILE_PX {
                let l = [tx - 1, tx, tx + 1].map(|x| row[x.clamp(0, w - 1) as usize]);
                let left = tx * TILE_PX - cam.x;
                let (from, end) = (left.max(x0), (left + TILE_PX).min(x1));
                let px = &mut fb.light[to + from as usize..to + end as usize];
                if l[0] == l[1] && l[1] == l[2] {
                    px.fill((l[1] + 0.5) as u8);
                    continue;
                }
                for (p, w) in px.iter_mut().zip(&across[(from - left) as usize..]) {
                    *p = (w[0] * l[0] + w[1] * l[1] + w[2] * l[2] + 0.5) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::Index;
    use crate::unit_art::MatchArt;
    use crate::view::draw_match;
    use autorts_sim::fights::{game_drawn_as, place};

    const CAM: Camera = Camera { x: 512, y: 0 };

    /// The canyon, every patch full, with a unit of player 1's at the top left of the view.
    fn canyon() -> Game {
        let mut g = game_drawn_as(autorts_sim::game::MAPS.iter().find(|m| m.0 == "canyon").unwrap().1, &[]);
        g.matter_per_patch_milli = 1_500_000;
        for n in &mut g.nodes {
            n.remaining_milli = 1_500_000;
        }
        place(&mut g, 1, "marine", 1, (20, 6));
        g.see_now();
        g
    }

    fn pass(g: &mut Game, art: &mut MatchArt, ticks: u64) {
        g.see_now();
        for _ in 0..ticks {
            g.world.tick += 1;
            art.update(g);
        }
    }

    fn drawn(g: &Game, art: &MatchArt) -> Framebuffer {
        let mut fb = Framebuffer::new();
        draw_match(&mut fb, g, CAM, Some(1), art, &[]);
        fb
    }

    /// Whether two pictures of the map are alike. (`draw_match`'s minimap shows both sides: the
    /// match screen draws the player's own over it.)
    fn same(a: &Framebuffer, b: &Framebuffer) -> bool {
        let view = ..VIEW_H as usize * FB_W;
        a.px[view] == b.px[view] && a.ground[view] == b.ground[view] && a.light[view] == b.light[view]
    }

    /// Two games alike but for what player 2 has done out of player 1's sight look the same to
    /// player 1, until they look; and then what they saw stays until they look again.
    #[test]
    fn what_happens_out_of_sight_isnt_shown() {
        let (mut g, mut plain) = (canyon(), canyon());
        let (mut art, mut plain_art) = (MatchArt::new(&g), MatchArt::new(&plain));
        // A building where player 1 has never been, hurt, and the resources near it used.
        let at = (36, 4);
        assert!(!g.explored(1, at.0, at.1));
        let barracks = g.building_kind_index(0, "barracks").unwrap();
        let id = g.add_building(barracks, 2, at.0, at.1, true);
        g.buildings[0].hp /= 2;
        let near = |n: &autorts_sim::game::Node| (30..46).contains(&n.rect.0) && n.rect.1 < 13;
        let sees = |g: &Game, (x, y, w, h): (i32, i32, i32, i32)| (y..y + h).any(|ty| (x..x + w).any(|tx| g.visible(1, tx, ty)));
        let used: Vec<usize> = (0..g.nodes.len()).filter(|&i| near(&g.nodes[i]) && !sees(&g, g.nodes[i].rect)).collect();
        assert!(!used.is_empty());
        for &i in &used {
            g.nodes[i].remaining_milli = 0;
        }
        pass(&mut g, &mut art, 20);
        pass(&mut plain, &mut plain_art, 20);
        assert!(same(&drawn(&g, &art), &drawn(&plain, &plain_art)), "never seen");
        let everything = |g: &Game, art: &MatchArt| {
            let mut fb = Framebuffer::new();
            draw_match(&mut fb, g, CAM, None, art, &[]);
            fb
        };
        assert!(!same(&everything(&g, &art), &everything(&plain, &plain_art)), "it's in the view");

        // Player 1 looks, and goes.
        let scout = |g: &mut Game| place(g, 1, "marine", 1, (at.0 - 2, at.1 + 1))[0];
        let (a, b) = (scout(&mut g), scout(&mut plain));
        pass(&mut g, &mut art, 20);
        pass(&mut plain, &mut plain_art, 20);
        assert!(g.can_see(1, Target::Building(id)));
        assert!(!same(&drawn(&g, &art), &drawn(&plain, &plain_art)), "seen");
        g.world.units.retain(|u| u.id != a);
        plain.world.units.retain(|u| u.id != b);
        pass(&mut g, &mut art, 20);
        pass(&mut plain, &mut plain_art, 20);
        assert!(!g.can_see(1, Target::Building(id)));
        let left = drawn(&g, &art);
        assert!(!same(&left, &drawn(&plain, &plain_art)), "remembered");

        // It comes down out of sight: player 1 doesn't know until they look again.
        g.buildings.clear();
        pass(&mut g, &mut art, 96);
        let bare = drawn(&g, &art);
        let body = |fb: &Framebuffer| -> Vec<Index> {
            let (x, y) = (at.0 * TILE_PX - CAM.x, at.1 * TILE_PX - CAM.y);
            (y..y + 64).flat_map(|y| (x..x + 96).map(move |x| (x, y))).map(|(x, y)| fb.get(x as usize, y as usize)).collect()
        };
        assert_eq!(body(&bare), body(&left), "as it was when it was last seen");
        assert_eq!(art.fog.of(1).remembered(&g).count(), 1);
        assert_eq!(art.fog.of(2).remembered(&g).count(), 0, "it was player 2's own");
        scout(&mut g);
        pass(&mut g, &mut art, 1);
        assert_eq!(art.fog.of(1).remembered(&g).count(), 0);
    }

    /// A shot shows between the first and the last of the ground under it that's in sight.
    #[test]
    fn a_shots_ends_in_the_dark_are_hidden() {
        // Low ground on both sides of a wall that nobody down there sees the top of.
        let map = vec![format!("{}#{}", ".".repeat(9), ".".repeat(38)); 16].join("\n");
        let mut g = game_drawn_as(&map, &[]);
        let own = Target::Unit(place(&mut g, 1, "marine", 1, (7, 8))[0]);
        g.see_now();
        let at = |x: i32| ((x * TILE_PX + 16) as f32, (8 * TILE_PX + 16) as f32);
        // Both ends' units gone since, so only the ground tells.
        let gone = Target::Unit(u32::MAX);
        let shows = |g: &Game, player, owner, a, b| shows(g, player, Ends { owner, from: gone, to: gone }, a, b);
        assert!(g.visible(1, 7, 8) && !g.visible(1, 9, 8) && g.visible(1, 11, 8) && !g.visible(1, 30, 8));
        // Over the wall, seen at both ends, all of it.
        assert_eq!((shows(&g, Some(1), 1, at(7), at(11)), shows(&g, Some(1), 2, at(11), at(7))), (0.0..=1.0, 0.0..=1.0));
        // From the dark: only the end of it. Into the dark: only the start.
        let (into, out) = (shows(&g, Some(1), 2, at(30), at(7)), shows(&g, Some(1), 1, at(7), at(30)));
        assert!(*into.start() > 0.5 && *into.end() == 1.0, "{into:?}");
        assert!(*out.start() == 0.0 && *out.end() < 0.5, "{out:?}");
        assert!(shows(&g, Some(1), 2, at(30), at(40)).is_empty());
        assert_eq!(shows(&g, None, 2, at(30), at(40)), 0.0..=1.0);
        // A player's own, from out there: all of it, and nothing with none of its way in sight.
        assert_eq!(shows(&g, Some(1), 1, at(30), at(7)), 0.0..=1.0);
        assert!(shows(&g, Some(1), 1, at(30), at(40)).is_empty());
        // From a unit, or at a building, that's in sight though the ground under its middle isn't.
        let far = (11..40).find(|&x| !g.visible(1, x, 8)).unwrap();
        let hall = g.add_building(g.building_kind_index(1, "hatchery").unwrap(), 2, far - 1, 7, true);
        let hall = Target::Building(hall);
        assert!(g.can_see(1, hall) && !g.visible(1, far + 1, 8));
        assert_eq!(super::shows(&g, Some(1), Ends { owner: 1, from: own, to: hall }, at(7), at(far + 1)), 0.0..=1.0);
        assert_eq!(super::shows(&g, Some(1), Ends { owner: 2, from: hall, to: own }, at(far + 1), at(7)), 0.0..=1.0);
        assert!(*super::shows(&g, Some(1), Ends { owner: 1, from: own, to: gone }, at(7), at(far + 1)).end() < 1.0);
    }

    /// A player's own building that's gone from a node is known to be gone, though it took the
    /// sight of the node with it.
    #[test]
    fn a_players_own_loss_is_known() {
        let mut g = canyon();
        let refinery = g.building_kind_index(0, "refinery").unwrap();
        let i = (0..g.nodes.len()).find(|&i| g.nodes[i].resource == autorts_sim::data::Resource::Energy && !g.explored(1, g.nodes[i].rect.0, g.nodes[i].rect.1)).unwrap();
        let mut art = MatchArt::new(&g);
        let (x, y, ..) = g.nodes[i].rect;
        g.add_building(refinery, 1, x, y, true);
        g.nodes[i].building = Some(g.buildings[0].id);
        pass(&mut g, &mut art, 1);
        assert!(node(&g, Some(art.fog.of(1)), i).built);
        assert!(!node(&g, Some(art.fog.of(2)), i).built);
        g.buildings.clear();
        g.nodes[i].building = None;
        pass(&mut g, &mut art, 1);
        assert!(!g.visible(1, x, y));
        assert!(!node(&g, Some(art.fog.of(1)), i).built);
    }

    /// A match opens in full light, though its art is made before anyone has looked.
    #[test]
    fn a_match_opens_lit() {
        let mut g = Game::demo();
        let mut art = MatchArt::new(&g);
        let (x, y) = g.start_tile(1).unwrap();
        assert_eq!(art.fog.light(1, x, y), UNSEEN);
        g.step();
        art.update(&g);
        assert_eq!(art.fog.light(1, x, y), LIT);
    }

    /// The light has no steps in it and stops at the panel, and what's drawn over it is lit.
    #[test]
    fn the_light_is_smooth() {
        let mut g = canyon();
        let mut art = MatchArt::new(&g);
        let far = place(&mut g, 1, "marine", 1, (40, 4))[0];
        pass(&mut g, &mut art, 20);
        g.world.units.retain(|u| u.id != far);
        pass(&mut g, &mut art, 20);
        let mut fb = drawn(&g, &art);
        let view = VIEW_H as usize;
        for y in 0..view {
            for x in 0..VIEW_W as usize {
                let l = fb.light[y * FB_W + x];
                assert!((UNSEEN..=LIT).contains(&l));
                assert!(x == 0 || l.abs_diff(fb.light[y * FB_W + x - 1]) <= 6, "({x}, {y})");
                assert!(y == 0 || l.abs_diff(fb.light[(y - 1) * FB_W + x]) <= 6, "({x}, {y})");
            }
        }
        for l in [UNSEEN, REMEMBERED, LIT] {
            assert!(fb.light[..view * FB_W].iter().filter(|&&p| p == l).count() > 5000, "{l}");
        }
        assert!(fb.light[view * FB_W..].iter().all(|&l| l == LIT));
        let dark = fb.light[..view * FB_W].iter().position(|&l| l == UNSEEN).unwrap();
        fb.set((dark % FB_W) as i32, (dark / FB_W) as i32, 1);
        assert_eq!(fb.light[dark], LIT);
    }

    /// Tiles brighten and dim over a few ticks as they come into sight and go out of it.
    #[test]
    fn the_light_comes_and_goes() {
        let mut g = canyon();
        let mut art = MatchArt::new(&g);
        let light = |art: &MatchArt| art.fog.light(1, 40, 4);
        assert_eq!((light(&art), art.fog.light(1, 20, 6)), (UNSEEN, LIT));
        let far = place(&mut g, 1, "marine", 1, (40, 4))[0];
        pass(&mut g, &mut art, 1);
        assert_eq!(light(&art), UNSEEN + PER_TICK as u8);
        pass(&mut g, &mut art, 11);
        assert_eq!(light(&art), LIT);
        g.world.units.retain(|u| u.id != far);
        pass(&mut g, &mut art, 1);
        assert_eq!(light(&art), LIT - PER_TICK as u8);
        pass(&mut g, &mut art, 11);
        assert_eq!(light(&art), REMEMBERED);
        assert_eq!(art.fog.light(2, 40, 4), UNSEEN);
    }
}
